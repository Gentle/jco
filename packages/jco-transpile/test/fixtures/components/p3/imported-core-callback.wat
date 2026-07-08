;; Two imported core modules, each lifting a callback-ABI async export.
;;
;; The transpiler cannot see an imported core's code, so whether its callback
;; may suspend is decided from what it is given: `waits-core` receives
;; `waitable-set.wait` (which always suspends) and `plain-core` does not.
(component
  (import "waits-core" (core module $Waits
    (import "" "mem" (memory 1))
    (import "" "task.return" (func (param i32)))
    (import "" "waitable-set.wait" (func (param i32 i32) (result i32)))
    (export "run" (func (result i32)))
    (export "run_cb" (func (param i32 i32 i32) (result i32)))))
  (import "plain-core" (core module $Plain
    (import "" "task.return" (func (param i32)))
    (export "run" (func (result i32)))
    (export "run_cb" (func (param i32 i32 i32) (result i32)))))

  (core module $Memory (memory (export "mem") 1))
  (core instance $memory (instantiate $Memory))

  (core func $task.return (canon task.return (result u32)))
  (core func $waitable-set.wait (canon waitable-set.wait (memory (core memory $memory "mem"))))

  (core instance $waits (instantiate $Waits
    (with "" (instance
      (export "mem" (memory $memory "mem"))
      (export "task.return" (func $task.return))
      (export "waitable-set.wait" (func $waitable-set.wait))))))
  (core instance $plain (instantiate $Plain
    (with "" (instance
      (export "task.return" (func $task.return))))))

  (func (export "run-waits") async (result u32)
    (canon lift (core func $waits "run") async (callback (core func $waits "run_cb"))))
  (func (export "run-plain") async (result u32)
    (canon lift (core func $plain "run") async (callback (core func $plain "run_cb"))))
)
