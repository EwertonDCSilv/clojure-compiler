(ns pushback-reader-capacity
  (:import (java.io ByteArrayInputStream IOException InputStreamReader PushbackReader)))

(defprotocol BufferedProbe
  (buffered-kind [r]))

(extend-type java.io.PushbackReader
  BufferedProbe
  (buffered-kind [_] :reader))

(defn source-reader []
  (InputStreamReader. (ByteArrayInputStream. (.getBytes "A😀B" "UTF-8")) "UTF-8"))

(let [r (PushbackReader. (source-reader) 2)]
  (prn (buffered-kind r) (instance? java.io.Closeable r) (.read r))
  (.unread r 120)
  (.unread r 121)
  (prn (try (.unread r 122) (catch IOException _ :full)))
  (prn (.read r) (.read r) (.read r) (.read r) (.read r) (.read r))
  (.close r)
  (.close r)
  (prn (try (.read r) (catch IOException _ :closed))
       (try (.unread r 1) (catch IOException _ :closed))))

(prn (try (PushbackReader. (source-reader) 0)
          (catch IllegalArgumentException _ :invalid)))

(with-open [r (PushbackReader. (source-reader) 1)]
  (prn (.read r)))
