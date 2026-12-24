(ns app.main
  (:require [lib.dyn :refer [located columned reset-line]]))

;; A macro binds a dynamic Var of its own namespace while another namespace
;; expands it, as core.match's `match` binds `*line*` (#1257).
(println (located 1))
(println (columned 2))
(println (reset-line 3))
