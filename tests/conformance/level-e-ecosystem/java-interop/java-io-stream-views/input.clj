(ns e.java-interop.java-io-stream-views
  (:require [clojure.edn :as edn])
  (:import (java.io ByteArrayInputStream ByteArrayOutputStream EOFException
                    IOException InputStream InputStreamReader OutputStream
                    OutputStreamWriter PushbackInputStream PushbackReader)))

;; Shape of io.pedestal.service.impl/function->input-stream and
;; io.pedestal.http.response: text written through an OutputStreamWriter over a
;; ByteArrayOutputStream becomes the bytes of a ByteArrayInputStream.
(defn function->input-stream [f]
  (with-open [bos (ByteArrayOutputStream. 1000)]
    (f bos)
    (-> bos .toByteArray ByteArrayInputStream.)))

(defn write-text [text]
  (fn [output-stream]
    (with-open [writer (OutputStreamWriter. output-stream)]
      (binding [*out* writer]
        (print text))
      (.flush writer))))

(defn read-all [^InputStream in]
  (loop [acc []]
    (let [b (.read in)]
      (if (= b -1) acc (recur (conj acc b))))))

(prn (read-all (function->input-stream (write-text "olá {:a 1}"))))
(let [bos (ByteArrayOutputStream.)]
  (.write bos 65)
  (.write bos 300)
  (prn (count (.toByteArray bos)) (read-all (ByteArrayInputStream. (.toByteArray bos)))))

;; Shape of io.pedestal.http.body-params: detect an empty body by reading one
;; byte and pushing it back, then read EDN through InputStreamReader and
;; PushbackReader.
(defn non-empty-input-stream [o]
  (when (instance? InputStream o)
    (let [pbis (PushbackInputStream. o)
          b    (.read pbis)]
      (when-not (= b -1)
        (.unread pbis b)
        pbis))))

(defn body [text] (function->input-stream (write-text text)))

(prn (non-empty-input-stream (body "")) (non-empty-input-stream "text"))
(let [in (non-empty-input-stream (body "{:id 7, :tags #{\"ü\"}}"))]
  (prn (instance? InputStream in)
       (-> in (InputStreamReader. "UTF-8") PushbackReader. (->> (edn/read {:eof nil})))))
(prn (edn/read {:eof :none} (PushbackReader. (InputStreamReader. (body "")))))

(prn (map #(instance? % (ByteArrayInputStream. (.toByteArray (ByteArrayOutputStream.))))
          [InputStream ByteArrayInputStream OutputStream])
     (map #(instance? % (ByteArrayOutputStream.)) [OutputStream ByteArrayOutputStream InputStream]))
(prn (try (throw (EOFException. "fim")) (catch IOException e [(instance? EOFException e) (ex-message e)])))
(prn (try (ByteArrayOutputStream. -1) (catch IllegalArgumentException e (ex-message e))))
