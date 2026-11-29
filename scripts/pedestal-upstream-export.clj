;; Reads an already-resolved local basis and namespace declarations without loading
;; upstream code. This manual oracle needs cached JVM jars; normal tests do not.
(require '[clojure.edn :as edn]
         '[clojure.data.json :as json]
         '[clojure.string :as str])
(import '[java.util.zip ZipFile]
        '[java.io PushbackReader StringReader]
        '[java.security MessageDigest]
        '[java.math BigInteger]
        '[java.util Base64])

(def entry-names
  ["io.pedestal.service.protocols" "io.pedestal.interceptor"
   "io.pedestal.interceptor.chain" "io.pedestal.http.route"
   "io.pedestal.connector" "io.pedestal.http.http-kit"])
(def basis (edn/read-string (slurp (first *command-line-args*))))
(def libs (:libs basis))
(def owners
  (into {} (for [[lib info] libs path (:paths info)] [path (str lib)])))
(def jars (filter #(str/ends-with? % ".jar") (:classpath-roots basis)))

(defn sha256 [source-bytes]
  (format "%064x" (BigInteger. 1 (.digest (MessageDigest/getInstance "SHA-256") source-bytes))))

(defn source-for [namespace-name]
  (let [base (-> namespace-name (str/replace "." "/") (str/replace "-" "_"))]
    (some (fn [path]
            (with-open [jar (ZipFile. path)]
              (some (fn [suffix]
                      (when-let [entry (.getEntry jar (str base suffix))]
                        (with-open [input (.getInputStream jar entry)]
                          {:artifact (owners path) :resource (str base suffix)
                           :bytes (.readAllBytes input)})))
                    [".clj" ".cljc"])))
          jars)))

(defn libspec [spec prefix]
  (cond
    (symbol? spec) [(str prefix spec)]
    (vector? spec) [(str prefix (first spec))]
    (seq? spec) (mapcat #(libspec % (str prefix (first spec) ".")) (rest spec))
    :else []))

(defn declaration [source-bytes]
  (binding [*read-eval* false *data-readers* {}
            *default-data-reader-fn* tagged-literal]
    (with-open [reader (PushbackReader. (StringReader. (String. source-bytes "UTF-8")))]
      (loop [remaining 64]
        (when (pos? remaining)
          (let [form (read {:read-cond :allow :features #{:clj} :eof nil} reader)]
            (cond
              (nil? form) nil
              (and (seq? form) (= 'ns (first form))) form
              :else (recur (dec remaining)))))))))

(defn node [namespace-name]
  (if (= namespace-name "clojure.core")
    {:name namespace-name :boundary "native-core-subset" :requires []}
    (if-let [{:keys [artifact resource] source-bytes :bytes} (source-for namespace-name)]
      (let [base {:name namespace-name :artifact artifact :resource resource
                  :source_sha256 (sha256 source-bytes)}]
        (try
          (let [form (declaration source-bytes)
                clauses (filter seq? (drop 2 form))
                require-clauses (filter #(#{:require :use :require-macros} (first %)) clauses)
                imports (mapcat rest (filter #(= :import (first %)) clauses))]
            (merge base
                   {:requires (vec (sort (distinct (mapcat #(mapcat (fn [x] (libspec x "")) (rest %)) require-clauses))))
                    :imports (vec (sort (mapcat #(if (sequential? %)
                                                   (map (fn [c] (str (first %) "." c)) (rest %))
                                                   [(str %)]) imports)))
                    :require_specs (mapv pr-str require-clauses)}
                   (when-not form {:boundary "no-ns-declaration-in-first-64-forms"})
                   (when (some #{namespace-name} entry-names)
                     {:source_base64 (.encodeToString (Base64/getEncoder) source-bytes)})))
          (catch Exception error
            (assoc base :requires [] :boundary "oracle-reader-error"
                   :reader_error (.getMessage error)))))
      {:name namespace-name :requires [] :boundary "no-source-in-reference-basis"})))

(def graph
  (loop [pending (into (sorted-set) entry-names) seen (sorted-map)]
    (if-let [namespace-name (first pending)]
      (if (contains? seen namespace-name)
        (recur (disj pending namespace-name) seen)
        (let [item (node namespace-name)]
          (recur (into (disj pending namespace-name) (:requires item)) (assoc seen namespace-name item))))
      (vec (vals seen)))))

(println
 (json/write-str
  {:roots (vec (sort (map str (keys (:deps basis)))))
   :artifacts (vec (for [[lib info] (sort-by (comp str key) libs)]
                     {:coordinate (str lib) :version (:mvn/version info)
                      :jar (first (:paths info))
                      :dependencies (vec (sort (for [[child detail] libs
                                                     :when (some #{lib} (:dependents detail))]
                                                 (str child))))}))
   :namespaces graph :entries entry-names}))
