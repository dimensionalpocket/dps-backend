import { describe, it, expect } from 'bun:test'
import { parsePort } from './siteForm'

describe('parsePort', () => {
  it('returns null for an empty value', () => {
    expect(parsePort('')).toBeNull()
  })

  it('returns null for a whitespace-only value', () => {
    expect(parsePort('   ')).toBeNull()
  })

  it('trims and parses a valid port', () => {
    expect(parsePort(' 8080 ')).toBe(8080)
  })

  it('rejects non-numeric values', () => {
    expect(() => parsePort('abc')).toThrow('Port must be a whole number between 1 and 65535')
  })

  it('rejects decimal values', () => {
    expect(() => parsePort('80.5')).toThrow('Port must be a whole number between 1 and 65535')
  })

  it('rejects values outside the valid port range', () => {
    expect(() => parsePort('0')).toThrow('Port must be a whole number between 1 and 65535')
    expect(() => parsePort('65536')).toThrow('Port must be a whole number between 1 and 65535')
  })
})
