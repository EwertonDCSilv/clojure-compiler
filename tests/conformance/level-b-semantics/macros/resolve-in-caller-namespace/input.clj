(ns app.main
  (:require [lib.guard :refer [kinds class-here?]])
  (:import (java.util UUID)))

(defrecord Oops [why])
(deftype Box [b])

(println (kinds Oops Box UUID String map no-such-name))
(println (class-here? Oops) (class-here? UUID) (class-here? inc))
