import type { SearchQuery } from "../../ipc/bindings/learn/SearchQuery";

const EVERY: SearchQuery = {
  text: null, domainIds: [], cardTypeIds: [], statuses: [], tags: [], topicId: null, collectionId: null, createdFrom: null, createdTo: null, sourceKinds: [],
  reviewFrom: null, reviewTo: null, overdueBefore: null, favoritesOnly: false, own: null, includeArchived: false, onlyArchived: false, sort: "title", limit: 60, offset: 0,
};

/** A search of cards that only says what it filters by. */
export const searchOf = (patch: Partial<SearchQuery>): SearchQuery => ({ ...EVERY, ...patch });
