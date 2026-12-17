(ns deftype-hints)
(defprotocol ReaderProbe
  (peek-char [reader])
  (read-char [reader])
  (reset-position [reader position]))
(deftype StringReader [^String source ^long size ^:unsynchronized-mutable ^long position]
  ReaderProbe
  (peek-char [_] (when (< position size) (nth source position)))
  (read-char [reader]
    (let [value (peek-char reader)]
      (set! position (inc position))
      value))
  (reset-position [_ value] (set! position (long value))))
(let [a (StringReader. "ab" 2 0)]
  (prn (peek-char a) (read-char a) (read-char a) (read-char a))
  (prn (reset-position a 1.9) (peek-char a)))
(let [b (->StringReader "z" 1.8 0)]
  (prn (peek-char b) (read-char b) (peek-char b)))
