;; A callback-ABI async export which reaches a JSPI-suspending host import
;; through wit-component's shim/fixup indirection.
;;
;; The main core is instantiated against the shim's trampoline before the host
;; import is lowered and patched into the shim's table by the fixup module, so
;; the import's suspending nature must be known before any core is analysed.
(component
  (import "host-call" (func $host-call (result u32)))

  (core module $Shim
    (type $t (func (result i32)))
    (table (export "$imports") 1 1 funcref)
    (func (export "0") (result i32)
      i32.const 0
      call_indirect (type $t)))
  (core instance $shim (instantiate $Shim))

  (core module $Main
    (import "" "host-call" (func $host-call (result i32)))
    (import "" "task.return" (func $task.return (param i32)))
    (func (export "run") (result i32)
      ;; YIELD: run the callback on the next turn
      i32.const 1)
    (func (export "run_cb") (param i32 i32 i32) (result i32)
      call $host-call
      call $task.return
      ;; EXIT
      i32.const 0))
  (core func $task.return (canon task.return (result u32)))
  (core instance $main (instantiate $Main
    (with "" (instance
      (export "host-call" (func $shim "0"))
      (export "task.return" (func $task.return))))))

  (core func $host-call-lowered (canon lower (func $host-call)))
  (core module $Fixup
    (type $t (func (result i32)))
    (import "" "$imports" (table 1 1 funcref))
    (import "" "0" (func (type $t)))
    (elem (table 0) (i32.const 0) func 0))
  (core instance (instantiate $Fixup
    (with "" (instance
      (export "$imports" (table $shim "$imports"))
      (export "0" (func $host-call-lowered))))))

  (func (export "run") async (result u32)
    (canon lift (core func $main "run") async (callback (core func $main "run_cb"))))
)
