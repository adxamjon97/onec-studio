# «Редактор»: a module of ~6800 lines, its check, «Magic» (align the code) and the check again
ARGS=(--open /data/ws/Big/Module.bsl)
WAIT=12
run() {
  shot open
  mark scroll; move 900 500; wheel 20; wheel -20
  # the frame that takes the aligned text lays the whole module out anew, as opening it does: its own limit
  mark magic "${MAGIC_MAX_MS:-150}"; click "${MAGIC_X:-592}" "${MAGIC_Y:-122}" 6
  shot magic
}
