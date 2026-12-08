locals {
  tags = {
    Project   = var.name
    Ephemeral = "true"
    ManagedBy = "terraform"
    Owner     = "alvieirvansyah"
  }
  suffix = random_string.suffix.result
  acr    = azurerm_container_registry.acr
  img    = "${azurerm_container_registry.acr.login_server}/%s:${var.image_tag}"
}

resource "random_string" "suffix" {
  length  = 5
  upper   = false
  special = false
}

resource "random_password" "rabbit" {
  length  = 24
  special = false
}

resource "azurerm_resource_group" "rg" {
  name     = "rg-${var.name}"
  location = var.location
  tags     = local.tags
}

# ---- observability -------------------------------------------------------------------------
resource "azurerm_log_analytics_workspace" "law" {
  name                = "log-${var.name}"
  location            = azurerm_resource_group.rg.location
  resource_group_name = azurerm_resource_group.rg.name
  sku                 = "PerGB2018"
  retention_in_days   = 30 # the service minimum; the workspace is destroyed with the group
  tags                = local.tags
}

# ---- registry ------------------------------------------------------------------------------
resource "azurerm_container_registry" "acr" {
  name                = "acrrsr${local.suffix}"
  location            = azurerm_resource_group.rg.location
  resource_group_name = azurerm_resource_group.rg.name
  sku                 = "Basic"
  admin_enabled       = true
  tags                = local.tags
}

# ---- Event Hubs with the Kafka API ---------------------------------------------------------
resource "azurerm_eventhub_namespace" "eh" {
  name                = "ehns-rsr-${local.suffix}"
  location            = azurerm_resource_group.rg.location
  resource_group_name = azurerm_resource_group.rg.name
  sku                 = "Standard" # the Kafka endpoint needs Standard
  capacity            = 1
  tags                = local.tags
}

resource "azurerm_eventhub" "events" {
  name              = "relay.events" # the Kafka topic name
  namespace_id      = azurerm_eventhub_namespace.eh.id
  partition_count   = 2
  message_retention = 1
}

resource "azurerm_eventhub_namespace_authorization_rule" "relay" {
  name                = "relay"
  namespace_name      = azurerm_eventhub_namespace.eh.name
  resource_group_name = azurerm_resource_group.rg.name
  listen              = true
  send                = true
  manage              = false
}

# ---- container apps ------------------------------------------------------------------------
resource "azurerm_container_app_environment" "env" {
  name                       = "cae-${var.name}"
  location                   = azurerm_resource_group.rg.location
  resource_group_name        = azurerm_resource_group.rg.name
  log_analytics_workspace_id = azurerm_log_analytics_workspace.law.id
  tags                       = local.tags
}

# RabbitMQ: the same image as locally, reached by the other apps over internal TCP ingress.
resource "azurerm_container_app" "rabbitmq" {
  name                         = "ca-rabbitmq"
  container_app_environment_id = azurerm_container_app_environment.env.id
  resource_group_name          = azurerm_resource_group.rg.name
  revision_mode                = "Single"
  tags                         = local.tags

  secret {
    name  = "rabbit-pass"
    value = random_password.rabbit.result
  }

  template {
    min_replicas = 1
    max_replicas = 1
    container {
      name   = "rabbitmq"
      image  = "docker.io/library/rabbitmq:3.13-alpine"
      cpu    = 0.5
      memory = "1Gi"
      env {
        name  = "RABBITMQ_DEFAULT_USER"
        value = "rsr"
      }
      env {
        name        = "RABBITMQ_DEFAULT_PASS"
        secret_name = "rabbit-pass"
      }
    }
  }

  ingress {
    external_enabled = false
    transport        = "tcp"
    target_port      = 5672
    exposed_port     = 5672
    traffic_weight {
      latest_revision = true
      percentage      = 100
    }
  }
}

locals {
  rabbit_url = "amqp://rsr:${random_password.rabbit.result}@ca-rabbitmq:5672"
  eh_kafka   = "${azurerm_eventhub_namespace.eh.name}.servicebus.windows.net:9093"
}

# Consumer: reads Event Hubs (Kafka API) and RabbitMQ and counts.
resource "azurerm_container_app" "consumer" {
  name                         = "ca-consumer"
  container_app_environment_id = azurerm_container_app_environment.env.id
  resource_group_name          = azurerm_resource_group.rg.name
  revision_mode                = "Single"
  tags                         = local.tags

  registry {
    server               = local.acr.login_server
    username             = local.acr.admin_username
    password_secret_name = "acr-password"
  }
  secret {
    name  = "acr-password"
    value = local.acr.admin_password
  }
  secret {
    name  = "rabbit-url"
    value = local.rabbit_url
  }
  secret {
    name  = "eh-connection"
    value = azurerm_eventhub_namespace_authorization_rule.relay.primary_connection_string
  }

  template {
    min_replicas = 1
    max_replicas = 1
    container {
      name   = "consumer"
      image  = format(local.img, "rsr-consumer")
      cpu    = 0.25
      memory = "0.5Gi"
      env {
        name  = "KAFKA_BROKERS"
        value = local.eh_kafka
      }
      env {
        name        = "KAFKA_SASL_PASSWORD"
        secret_name = "eh-connection"
      }
      env {
        name        = "RABBIT_URL"
        secret_name = "rabbit-url"
      }
    }
  }

  ingress {
    external_enabled           = true
    allow_insecure_connections = true
    target_port                = 8090
    traffic_weight {
      latest_revision = true
      percentage      = 100
    }
  }

  depends_on = [azurerm_eventhub.events]
}

# Relay A and relay B run as two containers of one app. Container Apps ingress carries no UDP,
# so the QUIC link between them runs over the shared localhost of the replica.
resource "azurerm_container_app" "relay" {
  name                         = "ca-relay"
  container_app_environment_id = azurerm_container_app_environment.env.id
  resource_group_name          = azurerm_resource_group.rg.name
  revision_mode                = "Single"
  tags                         = local.tags

  registry {
    server               = local.acr.login_server
    username             = local.acr.admin_username
    password_secret_name = "acr-password"
  }
  secret {
    name  = "acr-password"
    value = local.acr.admin_password
  }
  secret {
    name  = "rabbit-url"
    value = local.rabbit_url
  }
  secret {
    name  = "eh-connection"
    value = azurerm_eventhub_namespace_authorization_rule.relay.primary_connection_string
  }

  template {
    min_replicas = 1
    max_replicas = 1

    container {
      name   = "relay-b"
      image  = format(local.img, "rsr-relay")
      cpu    = 0.25
      memory = "0.5Gi"
      env {
        name  = "NODE"
        value = "relay-b"
      }
      env {
        name  = "GRPC_ADDR"
        value = "127.0.0.1:50052"
      }
      env {
        name  = "HTTP_ADDR"
        value = "127.0.0.1:8081"
      }
      env {
        name  = "QUIC_LISTEN"
        value = "127.0.0.1:4433"
      }
      env {
        name        = "RABBIT_URL"
        secret_name = "rabbit-url"
      }
    }

    container {
      name   = "relay-a"
      image  = format(local.img, "rsr-relay")
      cpu    = 0.25
      memory = "0.5Gi"
      env {
        name  = "NODE"
        value = "relay-a"
      }
      env {
        name  = "PEER_QUIC"
        value = "127.0.0.1:4433"
      }
      env {
        name  = "PEER_GRPC"
        value = "http://127.0.0.1:50052"
      }
      env {
        name  = "FORWARD_DUP_EVERY"
        value = "10"
      }
      env {
        name  = "KAFKA_BROKERS"
        value = local.eh_kafka
      }
      env {
        name        = "KAFKA_SASL_PASSWORD"
        secret_name = "eh-connection"
      }
      env {
        name  = "CONSUMER_URL"
        value = "http://ca-consumer" # internal call inside the environment (the relay client has no TLS feature)
      }
    }
  }

  ingress {
    external_enabled = true
    target_port      = 8080
    traffic_weight {
      latest_revision = true
      percentage      = 100
    }
  }

  depends_on = [azurerm_eventhub.events, azurerm_container_app.rabbitmq]
}
