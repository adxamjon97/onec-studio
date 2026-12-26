# «Базы»: the list of 150 bases in 12 folders; scrolling it, a base selected, searching
ARGS=(--section bases)
run() {
  shot list
  mark scroll; move 400 500; wheel 15; wheel -15
  mark select; click 400 300 1
  mark search; click 1115 26; type_text "b01"; shot search
}
