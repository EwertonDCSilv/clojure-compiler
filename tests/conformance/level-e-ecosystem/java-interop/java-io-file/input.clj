(ns java-io-file
  (:import [java.io ByteArrayInputStream File PushbackInputStream]))

;; Path normalization and decomposition, as ring.util.response builds them.
(def paths ["a" "a/b" "a//b/" "/" "/a" "/a/b/c.txt" "" "a/./b" "../x"])
(doseq [p paths]
  (let [f (File. p)]
    (println (pr-str [(.getPath f) (.getName f) (.getParent f) (str f) (.toString f)]))))

(println (pr-str (mapv #(.getPath %) [(File. "root" "index.html") (File. (File. "root") "a/b")
                                      (File. "" "x") (File. "root/" "/x")])))
(println (pr-str [File/separator File/separatorChar]))

;; Metadata of a path that does not exist.
(let [f (File. "no/such/file-431.txt")]
  (println (pr-str [(.exists f) (.isFile f) (.isDirectory f) (.length f)
                    (.lastModified f) (.delete f) (.listFiles f)])))

;; ring.util.response/safe-path? compares canonical paths of a root and a child.
(defn canonical [^File file] (.getCanonicalPath file))
(println (.startsWith (canonical (File. "root-431" "a/../b")) (canonical (File. "root-431"))))
(println (.startsWith (canonical (File. "root-431" "../escape")) (canonical (File. "root-431"))))
(println (= (.getAbsolutePath (File. "rel")) (str (.getAbsolutePath (File. "")) "/rel")))

;; ring.util.io/close! and ring.middleware.file-info dispatch on these classes.
(let [in (ByteArrayInputStream. (.getBytes "x"))]
  (println (pr-str [(instance? java.io.Closeable in)
                    (instance? java.io.Closeable (PushbackInputStream. in))
                    (instance? java.io.Closeable "x")
                    (instance? java.io.Closeable (File. "x"))
                    (instance? File (File. "x"))
                    (instance? File "x")])))
