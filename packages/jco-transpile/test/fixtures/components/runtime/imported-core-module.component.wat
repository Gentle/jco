;; A component which imports its core module rather than embedding it.
;;
;; The imported core itself imports a lowered host function, so both the
;; module lookup (via `getCoreModule`) and the (module, name) import object
;; passed to the imported core are exercised.
(component
  (import "double" (func $double (param "x" s32) (result s32)))
  (import "adder-core" (core module $adder
    (import "host" "double" (func (param i32) (result i32)))
    (export "add" (func (param i32 i32) (result i32)))))

  (core func $double-core (canon lower (func $double)))
  (core instance $host
    (export "double" (func $double-core)))
  (core instance $adder (instantiate $adder
    (with "host" (instance $host))))

  (func (export "add") (param "a" s32) (param "b" s32) (result s32)
    (canon lift (core func $adder "add")))
)
