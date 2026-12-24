const PORT_VALIDATION_MESSAGE = 'Port must be a whole number between 1 and 65535'

export function parsePort(value: string): number | null {
  const trimmed = value.trim()

  if (trimmed === '') {
    return null
  }

  if (!/^\d+$/.test(trimmed)) {
    throw new Error(PORT_VALIDATION_MESSAGE)
  }

  const port = Number(trimmed)

  if (!Number.isSafeInteger(port) || port < 1 || port > 65535) {
    throw new Error(PORT_VALIDATION_MESSAGE)
  }

  return port
}
