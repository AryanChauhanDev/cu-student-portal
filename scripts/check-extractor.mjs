// Run the actual Kotlin raw string, without unescaping it, against offline DOM fixtures.
import assert from "node:assert/strict";
import fs from "node:fs";
import vm from "node:vm";
const read = path => fs.readFileSync(new URL("../app/src/"+path, import.meta.url), "utf8");
const kotlin = read("main/java/com/aryan/custudentportal/domain/Logic.kt");
const js = kotlin.split('val EXTRACT_JS = """')[1].split('"""')[0].trim();
const extractor = new vm.Script(js, {filename:"CuimsParser.EXTRACT_JS"});
const pages = JSON.parse(read("test/resources/portal-pages.json"));
const visible = () => [{}];
const hidden = () => [];
const site = "https://students.cuchd.in";

function run(origin, rows, text, password = false) {
  const table = {
    getClientRects: visible,
    querySelectorAll: () => [{getClientRects:hidden}, ...rows.map(values => {
      const row = {
        getClientRects: visible, closest: selector => selector.startsWith("table,")?table:null,
        querySelectorAll: () => values.map(innerText => ({
          innerText, getClientRects:visible, closest:selector=>selector.startsWith("tr,")?row:null, querySelector:()=>null,
          getAttribute:()=>null
        }))
      };
      return row;
    })]
  };
  const document = {
    body: {innerText:text}, title:"Sample",
    querySelectorAll(selector) {
      if (selector === "input[type=password]") return password ? [{getClientRects:visible}] : [];
      if (selector === "table,[role=table],[role=grid]") return [{getClientRects:hidden}, table];
      return [];
    }
  };
  const payload = extractor.runInNewContext({document, location:{origin,pathname:"/student"},
    getComputedStyle: () => ({visibility:"visible"})});
  assert.equal(typeof payload, "string");
  return JSON.parse(payload);
}

let count = 0;
for (const origin of [site, "https://uims.cuchd.in"]) {
  for (const rows of Object.values(pages)) {
    const text = rows.map(row => row.join("\t")).join("\n");
    const page = run(origin, rows, text);
    assert.deepEqual(page.tables, [rows]);
    assert.equal(page.text, text);
    assert.equal(page.url, origin+"/student");
    count++;
  }
}
assert.deepEqual(run(site, [], "").tables, []);
assert.deepEqual(run(site, pages.profile, "Session expired"), {error:"login"});
assert.deepEqual(run(site, pages.profile, "", true), {error:"login"});
assert.deepEqual(run("https://example.invalid", pages.profile, ""), {error:"origin"});
console.log((count + 4)+" extractor fixtures passed");
