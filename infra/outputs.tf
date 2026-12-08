output "resource_group" {
  value = azurerm_resource_group.rg.name
}

output "acr_name" {
  value = azurerm_container_registry.acr.name
}

output "acr_login_server" {
  value = azurerm_container_registry.acr.login_server
}

output "relay_url" {
  value = "https://${azurerm_container_app.relay.ingress[0].fqdn}"
}

output "consumer_url" {
  value = "https://${azurerm_container_app.consumer.ingress[0].fqdn}"
}

output "eventhub_namespace" {
  value = azurerm_eventhub_namespace.eh.name
}
