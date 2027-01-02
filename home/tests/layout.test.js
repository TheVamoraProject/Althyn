// Run: node home/tests/layout.test.js
const assert = require("assert")
const fs = require("fs")
const src = fs.readFileSync(__dirname + "/../src/qml/layouts/homescreen/layout.js", "utf8").replace(".pragma library", "")
const L = new Function(src + "; return { canPlace, nearestFree, findFree, spring, displace, itemAt, canMerge, merge, normalize, reflow }")()

const app = (id, x, y) => ({ type: "app", id, x, y, width: 1, height: 1 })
const page = [app("a", 0, 0), app("b", 1, 0)]
assert(!L.canPlace(page, 0, 0, 1, 1, 4, 6))
assert(L.canPlace(page, 0, 0, 1, 1, 4, 6, page[0]))
assert.deepStrictEqual(L.nearestFree(page, 0, 0, 2, 2, 4, 6), { x: 0, y: 1 })
assert(L.itemAt(page, 0.5, 0.5).inner)
assert(!L.itemAt(page, 0.05, 0.5).inner)

const folder = L.merge(page[1], page[0], "f1")
assert.deepStrictEqual([folder.type, folder.apps], ["appfolder", ["a", "b"]])
assert.deepStrictEqual(L.merge(app("c"), folder, "f2").apps, ["a", "b", "c"])
assert.strictEqual(L.normalize(folder, id => id === "b").type, "app")
assert.strictEqual(L.normalize(L.merge(page[1], page[0], "f"), () => false), null)

const w = p => ({ type: "widget", package: p, x: 0, y: 0, width: 2, height: 2 })
const stack = L.merge(w("clock"), w("notes"), "s1")
assert.deepStrictEqual([stack.packages, stack.current], [["notes", "clock"], 1])
assert(L.canMerge(w("x"), stack) && !L.canMerge(app("a"), stack))

const pages = L.reflow([{ items: [folder, app("z", 5, 5)] }], 2, 1)
assert.strictEqual(pages.length, 1)
assert.strictEqual(pages[0][0].type, "appfolder")
const s = L.spring(1, 0.3)
assert(s.duration > 200 && s.duration < 600)
assert.strictEqual(s.curve.length, 54)
assert.deepStrictEqual(s.curve.slice(-2), [1, 1])
assert(L.spring(0.8, 0.3).curve.some((v, i) => i % 2 && v > 1), "underdamped overshoots")

// dropping b onto a's cell pushes a into the free neighbour; a full page refuses
assert.deepStrictEqual(L.displace(page, 0, 0, 1, 1, "app:b", 2, 1), { "app:a": { x: 1, y: 0 } })
assert.strictEqual(L.displace(page, 0, 0, 1, 1, "app:new", 2, 1), null)
console.log("layout ok")
