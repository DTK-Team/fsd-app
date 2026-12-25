/**
 * Contract chỉ có một trường `text` cho navbar. Quy ước: mỗi dòng là một chữ, theo thứ tự
 * thương hiệu, các liên kết, nút. Chỉ có một dòng thì liên kết và nút dùng chữ mặc định.
 */
export const NAV_DEFAULT_LINKS = ["Product", "Pricing", "Docs", "About"] as const;
export const NAV_DEFAULT_BUTTON = "Sign up";

export function parseNavbarText(text: string): string[] {
  const lines = text.split("\n");
  return lines.length > 1 ? lines : [text, ...NAV_DEFAULT_LINKS, NAV_DEFAULT_BUTTON];
}

/** Thay một chữ của navbar; các chữ còn lại đều mặc định thì chỉ lưu tên thương hiệu như cũ. */
export function replaceNavbarField(text: string, index: number, value: string): string {
  const fields = parseNavbarText(text);
  if (index < 0 || index >= fields.length) return text;
  fields[index] = value;
  const [brand, ...rest] = fields;
  const defaults = [...NAV_DEFAULT_LINKS, NAV_DEFAULT_BUTTON];
  const isDefault = rest.length === defaults.length && rest.every((v, i) => v === defaults[i]);
  return isDefault ? brand : fields.join("\n");
}
