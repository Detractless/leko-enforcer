export const COLLECTOR_ENDPOINT = "https://REPLACE_WITH_YOUR_WORKER.workers.dev/v1/captures";

export function isCollectorConfigured(endpoint = COLLECTOR_ENDPOINT) {
  return endpoint.startsWith("https://") && !endpoint.includes("REPLACE_WITH_YOUR_WORKER");
}
