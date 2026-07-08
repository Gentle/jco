;; `shim-lowered-callback.wat` with its shim and main cores imported rather
;; than embedded, as when cores are split out for content-addressed loading.
;;
;; Neither imported core's code is visible: the main core may suspend because
;; it is given the shim's trampoline, and the shim may suspend because under
;; JSPI its exported table may be patched with a suspending import.
(component
  (import "host-call" (func $host-call (result u32)))

  (import "shim-core" (core module $Shim
    (export "$imports" (table 1 1 funcref))
    (export "0" (func (result i32)))))
  (core instance $shim (instantiate $Shim))

  (import "main-core" (core module $Main
    (import "" "host-call" (func (result i32)))
    (import "" "task.return" (func (param i32)))
    (export "run" (func (result i32)))
    (export "run_cb" (func (param i32 i32 i32) (result i32)))))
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
