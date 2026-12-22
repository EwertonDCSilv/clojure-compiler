(ns e.java-interop-line-numbering-reader
  (:import (clojure.lang LineNumberingPushbackReader)
           (java.io BufferedReader ByteArrayInputStream InputStreamReader)))

;; clojure.lang.LineNumberingPushbackReader over native readers: read, unread,
;; line and column numbers with LF, CR and CRLF, readLine, and the class values
;; tools.reader's reader_types tests (#906).

(defn- text-reader
  "A java.io.Reader of string `s`."
  [s]
  (InputStreamReader. (ByteArrayInputStream. (.getBytes s "UTF-8")) "UTF-8"))

(defn- position [r] [(.getLineNumber r) (.getColumnNumber r)])

(defn- read-all
  "Reads every unit of `r`, recording each with the position after it."
  [r]
  (loop [out []]
    (let [c (.read r)]
      (if (neg? c)
        (conj out [:eof (position r)])
        (recur (conj out [(char c) (position r)]))))))

(let [r (LineNumberingPushbackReader. (text-reader "ab\ncd\r\nef\rg"))]
  (prn (instance? LineNumberingPushbackReader r) (instance? java.io.PushbackReader r)
       (instance? java.io.Reader r) (instance? BufferedReader r) (position r))
  (doseq [step (read-all r)] (prn step)))

(let [r (LineNumberingPushbackReader. (text-reader "xy\nz"))]
  (.read r)
  (.unread r (int \x))
  (prn (position r) (char (.read r)) (position r))
  (.read r) (.read r)
  (prn (position r))
  (.unread r (int \newline))
  (prn (position r) (char (.read r)) (position r))
  (prn (try (do (.unread r 1) (.unread r 2) :no-error)
            (catch java.io.IOException e (.getMessage e)))))

(let [r (LineNumberingPushbackReader. (text-reader "first line\r\nsecond\n\nlast"))]
  (prn (.readLine r) (position r))
  (prn (char (.read r)) (.readLine r) (position r))
  (prn (.readLine r) (.readLine r) (.readLine r) (position r)))

(let [r (LineNumberingPushbackReader. (text-reader "é\u00e0\r\n\u4e2d"))]
  (prn (.readLine r) (position r) (.readLine r) (position r) (.read r) (position r)))

(prn (instance? BufferedReader (text-reader "s"))
     (instance? LineNumberingPushbackReader (text-reader "s")))
