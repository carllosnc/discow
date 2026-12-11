# Issues & Improvement Opportunities

This document outlines identified issues and improvement opportunities for the Discow project.

## Current Repository Status

The Discow repository has 4 issues listed in GitHub but they're not accessible directly. Based on my analysis of the codebase, I've identified several areas that could be improved or worked on.

## Major Issues & Improvements

### 1. Browser Cache Detection Enhancement
**Status: Enhancement**
- **Problem**: Current browser cache detection is limited to Chrome and Firefox
- **Details**: Missing support for Edge, Safari, and newer browser versions
- **Impact**: Users may miss cleaning opportunities for various browsers
- **Proposed Solution**: Expand browser cache detection rules to include:
  - Microsoft Edge caches
  - Safari browser caches
  - Additional cache locations for existing browsers

### 2. Build Artifact Detection Improvements
**Status: Enhancement**
- **Problem**: Limited project marker support in build artifact detection
- **Details**: Missing support for newer project files like `pyproject.toml`, `go.mod`, etc.
- **Impact**: May incorrectly flag or miss legitimate build artifacts
- **Proposed Solution**: 
  - Add more project markers for different languages
  - Improve exclusion logic for global toolchains
  - Enhance detection of nested build artifacts

### 3. Error Handling & User Feedback
**Status: Enhancement**
- **Problem**: Limited error handling in UI components
- **Details**: No specific feedback when scanning fails or operations encounter issues
- **Impact**: Users may not understand why certain operations fail
- **Proposed Solution**:
  - Add more robust error messages
  - Implement better status reporting during long operations
  - Improve user feedback for edge cases

### 4. Documentation & Developer Experience
**Status: Enhancement**
- **Problem**: Limited documentation for developers
- **Details**: No clear contribution guidelines or API documentation
- **Impact**: Difficult for new contributors to understand the codebase
- **Proposed Solution**:
  - Add developer documentation
  - Create contribution guidelines
  - Improve inline documentation

## Technical Debt

### 5. Code Structure Improvements
**Status: Maintenance**
- **Problem**: Some areas could benefit from refactoring
- **Details**: Logic in cleanup.rs and safety.rs could be made more modular
- **Impact**: Increased complexity for future enhancements
- **Proposed Solution**: 
  - Modularize rule matching functions
  - Improve test coverage for edge cases
  - Consider performance optimizations

### 6. Testing Coverage Gaps
**Status: Maintenance**
- **Problem**: Limited testing for edge cases
- **Details**: Some complex directory structures or edge case scenarios aren't tested
- **Impact**: Risk of regressions with new features
- **Proposed Solution**:
  - Add more comprehensive test cases
  - Test boundary conditions
  - Add integration tests

## Priority Recommendations

1. **High Priority**: Browser cache detection enhancement
2. **Medium Priority**: Build artifact detection improvements  
3. **Medium Priority**: Error handling and user feedback
4. **Low Priority**: Documentation and developer experience

## How to Contribute

1. Pick an issue from the list above
2. Create a new branch for your work
3. Implement the fix/enhancement
4. Add tests if applicable
5. Submit a pull request with a clear description of changes

This project is built with Rust and GPUI, following a three-crate architecture (core, win, ui).