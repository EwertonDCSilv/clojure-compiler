(ns lib.dyn)

(def ^:dynamic *line* nil)
(def ^:dynamic *col*)

(defn at [] *line*)

(defmacro located [x]
  (binding [*line* 7] (list 'quote [(at) x])))

(defmacro columned [x]
  (binding [*col* 3] (list 'quote [*col* x])))

(defmacro reset-line [x]
  (binding [*line* 1]
    (set! *line* 9)
    (list 'quote [(at) (str (var *line*)) x])))
