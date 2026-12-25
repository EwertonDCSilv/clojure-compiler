(ns lib.api
  (:require [lib.flows]))

;; Re-exported macros, as state-flow.api writes them (#1308).
(def twice #'lib.flows/twice)
(.setMacro #'twice)

(def unless #'lib.flows/unless)
(.setMacro #'unless)
