variable "subscription_id" {
  type        = string
  description = "Azure subscription id (from az account show)"
}

variable "location" {
  type    = string
  default = "southeastasia"
}

variable "name" {
  type    = string
  default = "rust-stream-relay"
}

variable "image_tag" {
  type    = string
  default = "v1"
}
