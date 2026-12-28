const MAX_BOARD_NAME_LENGTH = 100;
const FORBIDDEN_FILENAME_RE = /[\\/:*?"<>|]/;
const WINDOWS_RESERVED_NAME_RE = /^(CON|PRN|AUX|NUL|COM[1-9]|LPT[1-9])(\..*)?$/i;

function hasControlChar(value: string): boolean {
  for (let i = 0; i < value.length; i += 1) {
    const code = value.charCodeAt(i);
    if (code <= 0x1f || code === 0x7f) return true;
  }
  return false;
}

export function normalizeBoardBaseName(raw: string): string {
  return raw
    .trim()
    .replace(/\.fsd$/i, "")
    .trim();
}

export function validateBoardName(raw: string, existingNames?: Iterable<string>): string | null {
  const name = normalizeBoardBaseName(raw);
  if (!name) return "Tên file không được để trống.";
  if (name.length > MAX_BOARD_NAME_LENGTH) return "Tên file không được vượt quá 100 ký tự.";
  if (
    FORBIDDEN_FILENAME_RE.test(name) ||
    hasControlChar(name) ||
    name === "." ||
    name === ".." ||
    name.endsWith(".") ||
    WINDOWS_RESERVED_NAME_RE.test(name)
  ) {
    return "Tên file không được chứa ký tự đặc biệt.";
  }
  if (existingNames) {
    const normalizedLower = name.toLowerCase();
    for (const existing of existingNames) {
      if (normalizeBoardBaseName(existing).toLowerCase() === normalizedLower) {
        return `Tên file "${name}.fsd" đã tồn tại.`;
      }
    }
  }
  return null;
}
