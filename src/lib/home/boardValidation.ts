const MAX_BOARD_NAME_LENGTH = 100;
const FORBIDDEN_FILENAME_RE = /[\\/:*?"<>|]/;

export function validateBoardName(raw: string): string | null {
  const name = raw.trim();
  if (!name) return "Tên file không được để trống.";
  if (name.length > MAX_BOARD_NAME_LENGTH) return "Tên file không được vượt quá 100 ký tự.";
  if (FORBIDDEN_FILENAME_RE.test(name)) return "Tên file chứa ký tự không được phép.";
  return null;
}
