(ns app.main
  (:use [lib.shapes :as s]
        [lib.colors :as c :only [pick]]))

;; A :use libspec with :as declares the alias, as core.match's
;; clojure.core.match.array does with ::m/array (#1256).
(println ::s/kind (s/area 2 3) (area 4 5) s/unit unit)
(println ::c/hue (c/pick 1) (pick 2) (count c/primary))
