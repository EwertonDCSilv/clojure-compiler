(ns lib.util)

(def greeting "hello")

(defn shout
  "Appends an exclamation mark to `s`."
  [s]
  (str s "!"))

(defn twice
  "Returns `x` doubled."
  [x]
  (* 2 x))

(defprotocol Reader
  (read-char [reader] "Returns the reader's next character."))

(defrecord FixedReader [ch]
  Reader
  (read-char [_] ch))

(defn read-line
  "Returns the supplied line unchanged."
  [line]
  line)
