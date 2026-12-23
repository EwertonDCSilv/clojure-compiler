;; Compiler-owned native `clojure.zip` namespace (issue #1216).
;;
;; Embedded like `clojure.walk`: `(:require [clojure.zip :as z])` resolves
;; offline to this file. rewrite-clj, cljfmt, core.unify, meander, data.zip,
;; midje and gloss navigate and edit trees with it.
;;
;; A location ("loc") is the vector `[node path]` whose metadata holds the
;; zipper's three functions under `:zip/branch?`, `:zip/children` and
;; `:zip/make-node`. `path` is nil at the root, the keyword `:end` after `next`
;; walked past the last node, and otherwise a map with `:l` (the left siblings,
;; a vector), `:r` (the right siblings, a seq), `:pnodes` (the parent nodes from
;; the root, a vector), `:ppath` (the parent's path) and `:changed?` (true once
;; an edit below the parent must rebuild it). This is the layout of Clojure
;; 1.12.5, so printed locations and paths match the JVM.
;;
;; Differences from Clojure/JVM 1.12.5: none intended. Navigation is
;; persistent: every operation returns a new location and never changes the
;; tree it was given. Operations that the JVM rejects throw `Exception` with
;; the JVM's message.
(ns clojure.zip
  (:refer-clojure :exclude [replace remove next]))

(defn- with-loc-meta
  "The location vector `loc-vector` with the zipper functions of `loc`."
  [loc loc-vector]
  (with-meta loc-vector (meta loc)))

(defn zipper
  "A location at `root` of a zipper whose nodes are branches when `branch?`
  returns true, whose `children` returns a seq of a branch's children and whose
  `make-node` builds a branch from an existing node and a seq of children."
  [branch? children make-node root]
  (with-meta [root nil]
    {:zip/branch? branch? :zip/children children :zip/make-node make-node}))

(defn seq-zip
  "A zipper over nested seqs: every seq is a branch. Rebuilt branches keep the
  metadata of the node they replace."
  [root]
  (zipper seq?
          identity
          (fn [node children] (with-meta children (meta node)))
          root))

(defn vector-zip
  "A zipper over nested vectors: every vector is a branch. Rebuilt branches are
  vectors and keep the metadata of the node they replace."
  [root]
  (zipper vector?
          seq
          (fn [node children] (with-meta (vec children) (meta node)))
          root))

(defn xml-zip
  "A zipper over the maps that `clojure.xml/parse` produces: a node that is not
  a string is a branch whose children are its `:content`."
  [root]
  (zipper (complement string?)
          (comp seq :content)
          (fn [node children]
            (assoc node :content (and children (apply vector children))))
          root))

(defn node
  "The node at `loc`."
  [loc]
  (nth loc 0))

(defn- loc-path
  "The path of `loc`: nil at the root, `:end`, or the path map."
  [loc]
  (nth loc 1))

(defn branch?
  "Whether the node at `loc` is a branch for its zipper."
  [loc]
  ((:zip/branch? (meta loc)) (node loc)))

(defn children
  "The children of the branch at `loc`. Throws `Exception` at a leaf, as on the
  JVM."
  [loc]
  (if (branch? loc)
    ((:zip/children (meta loc)) (node loc))
    (throw (Exception. "called children on a leaf node"))))

(defn make-node
  "A new branch built by the zipper of `loc` from `node` and `children`; the
  location itself is not changed."
  [loc node children]
  ((:zip/make-node (meta loc)) node children))

(defn path
  "The nodes from the root down to, but excluding, the node at `loc`, or nil at
  the root."
  [loc]
  (:pnodes (loc-path loc)))

(defn lefts
  "A seq of the left siblings of the node at `loc`, or nil."
  [loc]
  (seq (:l (loc-path loc))))

(defn rights
  "A seq of the right siblings of the node at `loc`, or nil."
  [loc]
  (:r (loc-path loc)))

(defn down
  "The location of the leftmost child of the branch at `loc`, or nil when the
  node is a leaf or has no children."
  [loc]
  (when (branch? loc)
    (let [parent (node loc)
          parent-path (loc-path loc)
          [first-child & more :as kids] (children loc)]
      (when kids
        (with-loc-meta loc
          [first-child
           {:l []
            :pnodes (if parent-path (conj (:pnodes parent-path) parent) [parent])
            :ppath parent-path
            :r more}])))))

(defn up
  "The location of the parent of the node at `loc`, or nil at the root. The
  parent is rebuilt with `make-node` when a child below it changed."
  [loc]
  (let [{:keys [l r pnodes ppath changed?]} (loc-path loc)]
    (when pnodes
      (let [parent (peek pnodes)]
        (with-loc-meta loc
          (if changed?
            [(make-node loc parent (concat l (cons (node loc) r)))
             (and ppath (assoc ppath :changed? true))]
            [parent ppath]))))))

(defn end?
  "Whether `loc` is the end of a depth-first walk with `next`."
  [loc]
  (= :end (loc-path loc)))

(defn root
  "The root node, with every edit applied, reached by moving up from `loc`."
  [loc]
  (if (end? loc)
    (node loc)
    (if-let [parent (up loc)]
      (recur parent)
      (node loc))))

(defn right
  "The location of the right sibling of the node at `loc`, or nil."
  [loc]
  (let [{l :l [sibling & more :as siblings] :r :as p} (loc-path loc)]
    (when (and p siblings)
      (with-loc-meta loc [sibling (assoc p :l (conj l (node loc)) :r more)]))))

(defn rightmost
  "The location of the rightmost sibling of the node at `loc`, or `loc` itself
  when it is the rightmost."
  [loc]
  (let [{:keys [l r] :as p} (loc-path loc)]
    (if (and p r)
      (with-loc-meta loc
        [(last r) (assoc p :l (apply conj l (node loc) (butlast r)) :r nil)])
      loc)))

(defn left
  "The location of the left sibling of the node at `loc`, or nil."
  [loc]
  (let [{:keys [l r] :as p} (loc-path loc)]
    (when (and p (seq l))
      (with-loc-meta loc [(peek l) (assoc p :l (pop l) :r (cons (node loc) r))]))))

(defn leftmost
  "The location of the leftmost sibling of the node at `loc`, or `loc` itself
  when it is the leftmost."
  [loc]
  (let [{:keys [l r] :as p} (loc-path loc)]
    (if (and p (seq l))
      (with-loc-meta loc
        [(first l) (assoc p :l [] :r (concat (rest l) [(node loc)] r))])
      loc)))

(defn- edited-path
  "Path `p` of a location whose subtree changed. Throws `Exception` with
  `message` at the root, where there is no sibling list to edit."
  [p message]
  (if (nil? p)
    (throw (Exception. message))
    (assoc p :changed? true)))

(defn insert-left
  "`loc` with `item` inserted as its left sibling, without moving. Throws
  `Exception` at the root."
  [loc item]
  (let [p (edited-path (loc-path loc) "Insert at top")]
    (with-loc-meta loc [(node loc) (assoc p :l (conj (:l p) item))])))

(defn insert-right
  "`loc` with `item` inserted as its right sibling, without moving. Throws
  `Exception` at the root."
  [loc item]
  (let [p (edited-path (loc-path loc) "Insert at top")]
    (with-loc-meta loc [(node loc) (assoc p :r (cons item (:r p)))])))

(defn replace
  "`loc` with its node replaced by `node`, without moving."
  [loc node]
  (with-loc-meta loc [node (assoc (loc-path loc) :changed? true)]))

(defn edit
  "`loc` with its node replaced by `(apply f node args)`, without moving."
  [loc f & args]
  (replace loc (apply f (node loc) args)))

(defn insert-child
  "`loc` with `item` inserted as the leftmost child of its branch, without
  moving."
  [loc item]
  (replace loc (make-node loc (node loc) (cons item (children loc)))))

(defn append-child
  "`loc` with `item` inserted as the rightmost child of its branch, without
  moving."
  [loc item]
  (replace loc (make-node loc (node loc) (concat (children loc) [item]))))

(defn- deepest-rightmost
  "The location reached from `loc` by moving down to the rightmost child while
  the node is a branch with children."
  [loc]
  (if-let [child (and (branch? loc) (down loc))]
    (recur (rightmost child))
    loc))

(defn next
  "The next location in a depth-first walk from `loc`. Past the last node it is
  `[root-node :end]`, for which `end?` is true and `next` returns itself."
  [loc]
  (if (end? loc)
    loc
    (or (and (branch? loc) (down loc))
        (right loc)
        (loop [p loc]
          (if-let [parent (up p)]
            (or (right parent) (recur parent))
            [(node p) :end])))))

(defn prev
  "The previous location in a depth-first walk from `loc`, or nil at the root."
  [loc]
  (if-let [left-loc (left loc)]
    (deepest-rightmost left-loc)
    (up loc)))

(defn remove
  "Removes the node at `loc` and returns the location that a depth-first walk
  would have visited before it. Throws `Exception` at the root."
  [loc]
  (let [{:keys [l pnodes ppath r] :as p} (edited-path (loc-path loc) "Remove at top")]
    (if (pos? (count l))
      (deepest-rightmost (with-loc-meta loc [(peek l) (assoc p :l (pop l))]))
      (with-loc-meta loc
        [(make-node loc (peek pnodes) r)
         (and ppath (assoc ppath :changed? true))]))))
