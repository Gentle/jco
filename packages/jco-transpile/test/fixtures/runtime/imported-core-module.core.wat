;; Core module supplied by the host for `imported-core-module.component.wat`.
(module
  (import "host" "double" (func $double (param i32) (result i32)))
  (func (export "add") (param i32 i32) (result i32)
    local.get 0
    call $double
    local.get 1
    i32.add
  )
)
