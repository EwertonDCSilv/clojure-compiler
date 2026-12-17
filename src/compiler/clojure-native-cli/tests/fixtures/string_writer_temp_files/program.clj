(ns main (:import [java.io File StringWriter]))

(let [w (StringWriter.)]
  (.write w "ab")
  (.write w (int \c))
  (.write w "xdefx" 1 3)
  (.flush w)
  (println (str w) (.toString w))
  (println (type w) (instance? java.io.Writer w) (instance? java.io.Closeable w)))
(println (with-open [w (java.io.StringWriter.)]
           (.write ^java.io.Writer w "in with-open")
           (str w)))
(println (binding [*out* (StringWriter.)] (print "bound") (str *out*)))

(let [f (File/createTempFile "rewrite" ".clj")
      g (File/createTempFile "plain" nil)
      path (.toPath f)]
  (try
    (spit f "[1 2]")
    (println (slurp f) (slurp (.getPath f)) (.exists f) (.isFile f))
    (println (.startsWith (.getName f) "rewrite") (.endsWith (.getName f) ".clj")
             (.endsWith (.getName g) ".tmp") (= (.getPath f) (.getPath g)))
    (println (= (str path) (.getPath f)) (= f (.toFile path)))
    (finally
      (java.nio.file.Files/delete path)
      (java.nio.file.Files/delete (.toPath g))))
  (println (.exists f) (.exists g))
  (println (try (java.nio.file.Files/delete path) :deleted
                (catch java.nio.file.NoSuchFileException e
                  [(= (ex-message e) (.getPath f)) (instance? java.io.IOException e)]))))
(println (try (File/createTempFile "ab" ".x") (catch IllegalArgumentException e (ex-message e))))
(println (try (File/createTempFile "abc" ".x" (File. "/nonexistent-cljn-dir"))
              (catch java.io.IOException e [(class e) (ex-message e)])))
