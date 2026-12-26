# «Загрузки»: the tree of the release catalog from the cache (600 products, 300 versions of the open one)
ARGS=(--section releases --product Product0002)
run() {
  shot tree
  mark scroll; move 400 500; wheel 20; wheel -20
  mark search; click 480 84; type_text "product"; shot search
  mark scroll-all; move 400 500; wheel 30; wheel -30
}
