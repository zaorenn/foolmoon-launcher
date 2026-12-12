// The words of src/launcher/forms.tsx, in Turkish and English. Both languages need the same keys (tests/i18n.test.ts).

export const T = {
  tr: {
    newSnippet: 'Snippet oluştur', editSnippet: 'Snippet’i düzenle', newLink: 'Hızlı bağlantı oluştur', editLink: 'Hızlı bağlantıyı düzenle',
    name: 'Ad', text: 'Metin', keyword: 'Anahtar kelime', url: 'Bağlantı',
    kwHint: 'Herhangi bir uygulamada bunu yazınca metin yerine geçer. Örnek: ;adres',
    textHint: 'Yer tutucular: {clipboard} {date} {time} {datetime} {day} {cursor}',
    urlHint: 'Sorgunun gireceği yere {query} yaz. Dosya yolu ya da uygulama da olur.',
    linkKwHint: 'Aramada önüne yazınca doğrudan buraya gider. Örnek: “yt kedi”',
    save: 'Kaydet', del: 'Sil', sure: 'Silinsin mi?', back: 'Geri', preview: 'Önizleme', taken: 'Bu anahtar kelime başka bir snippet’te var.', takenLink: 'Bu anahtar kelime başka bir hızlı bağlantıda var.', need: 'Ad ve içerik gerekli.',
  },
  en: {
    newSnippet: 'Create Snippet', editSnippet: 'Edit Snippet', newLink: 'Create Quicklink', editLink: 'Edit Quicklink',
    name: 'Name', text: 'Text', keyword: 'Keyword', url: 'Link',
    kwHint: 'Type this in any app and it turns into the text. Example: ;addr',
    textHint: 'Placeholders: {clipboard} {date} {time} {datetime} {day} {cursor}',
    urlHint: 'Put {query} where the search text goes. A file path or app works too.',
    linkKwHint: 'Type it before a search to jump straight here. Example: “yt cats”',
    save: 'Save', del: 'Delete', sure: 'Delete it?', back: 'Back', preview: 'Preview', taken: 'Another snippet already uses this keyword.', takenLink: 'Another quicklink already uses this keyword.', need: 'Name and content are required.',
  },
};
