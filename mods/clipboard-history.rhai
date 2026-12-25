// name: Clipboard history
// author: Resolutefemi
// description: Keeps recent clipboard items in memory, searchable from Alt+Space
// permissions: clipboard

// Kept in memory only (save_mem/load_mem): never written to disk, and private copies from password managers are skipped.
on clipboard(text) {
    if text == "" { return }
    let items = load_mem("history", []);
    items = items.filter(|x| x != text);
    items.insert(0, text);
    if items.len() > 25 { items.truncate(25) }
    save_mem("history", items);
}

search q {
    let items = load_mem("history", []);
    let ql = q.to_lower();
    let out = [];
    for item in items {
        if ql == "" || item.to_lower().contains(ql) {
            let preview = if item.len() > 60 { item.sub_string(0, 60) + "..." } else { item };
            out.push(#{ title: preview, subtitle: "Copy from clipboard history", copy: item });
        }
    }
    out
}
