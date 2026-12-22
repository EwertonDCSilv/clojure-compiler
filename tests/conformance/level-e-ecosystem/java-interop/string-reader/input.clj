(ns e.java-interop.string-reader
  (:import (java.io StringReader PushbackReader)
           (clojure.lang LineNumberingPushbackReader)))

(defn show [x & xs]
  (println (reduce (fn [acc y] (str acc " " (pr-str y))) (pr-str x) xs)))

(defn read-all [r]
  (loop [units []]
    (let [u (.read r)]
      (if (neg? u) units (recur (conj units u))))))

(show (.read (StringReader. "ab")))
(show (read-all (StringReader. "héllo")))
(show (read-all (StringReader. "a😀b")))
(show (read-all (StringReader. "")))
(let [r (StringReader. "xy")]
  (show (.ready r) (.read r) (.read r) (.read r) (.read r) (.ready r))
  (.close r)
  (.close r)
  (show (try (.read r) (catch java.io.IOException e (.getMessage e))))
  (show (try (.ready r) (catch java.io.IOException e (.getMessage e)))))
(let [r (LineNumberingPushbackReader. (StringReader. "1\n\n\n2"))]
  (show (.getLineNumber r) (.read r) (.read r) (.getLineNumber r))
  (show (.read r) (.read r) (.getLineNumber r) (.read r) (.read r)))
(let [r (PushbackReader. (StringReader. "ab"))]
  (let [c (.read r)]
    (.unread r c)
    (show c (.read r) (.read r) (.read r))))
(let [r (PushbackReader. (StringReader. "a😀") 2)]
  (show (.read r) (.read r) (.read r) (.read r)))
(with-open [r (StringReader. "q")]
  (show (.read r)))
(show (instance? java.io.Reader (StringReader. "")) (instance? StringReader (StringReader. "")))
(show (try (StringReader. nil) (catch NullPointerException _ :npe)))
