export interface KeywordInfo {
  id: string;
  display_name: string;
  photo_count: number;
}

export interface SessionKeywords {
  name: string;
  path: string;
  tagged_photo_count: number;
  keywords: KeywordInfo[];
}

export interface KeywordReport {
  sessions: SessionKeywords[];
  keywords: KeywordInfo[];
}

export interface InitResult {
  last_path: string | null;
  recovered: boolean;
}

export interface ScanResult {
  total_keywords: number;
  total_sessions: number;
  failed_files: number;
}
