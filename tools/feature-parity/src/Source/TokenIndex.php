<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\FeatureParity\Source;

final class TokenIndex
{
    private function __construct(
        private readonly array $chunksByToken,
    ) {}

    public static function fromSources(iterable $sources, string $functionStart): self
    {
        $chunksByToken = [];
        $chunkId = 0;
        foreach ($sources as $source) {
            foreach (\preg_split('/(?=' . $functionStart . ')/m', $source) as $function) {
                \preg_match_all('/[A-Za-z_][A-Za-z0-9_]*/', $function, $matches);
                ++$chunkId;
                foreach (\array_unique($matches[0]) as $token) {
                    $chunksByToken[$token][$chunkId] = true;
                }
            }
        }

        return new self($chunksByToken);
    }

    public static function fromSdk(Sdk $sdk): self
    {
        return self::fromSources(self::sources($sdk), $sdk->language->functionStart());
    }

    public function chunksOf(array $tokens): array
    {
        $chunks = [];
        foreach ($tokens as $token) {
            $chunks += $this->chunksByToken[$token] ?? [];
        }

        return $chunks;
    }

    private static function sources(Sdk $sdk): \Generator
    {
        foreach ($sdk->roots as $root) {
            $rootDir = "{$sdk->dir}/$root";
            if (!\is_dir($rootDir)) {
                throw new \InvalidArgumentException("Source root of {$sdk->name} not found: $rootDir");
            }
            $files = new \RecursiveIteratorIterator(new \RecursiveDirectoryIterator($rootDir, \FilesystemIterator::SKIP_DOTS));
            foreach ($files as $file) {
                $relative = \ltrim(\substr($file->getPathname(), \strlen($sdk->dir)), '/');
                $relative = \str_starts_with($relative, './') ? \substr($relative, 2) : $relative;
                if (\in_array($file->getExtension(), $sdk->language->extensions(), true) && !self::isExcluded($relative, $sdk->exclude)) {
                    yield \file_get_contents($file->getPathname());
                }
            }
        }
    }

    private static function isExcluded(string $path, array $patterns): bool
    {
        foreach ($patterns as $pattern) {
            if (\preg_match($pattern, $path) === 1) {
                return true;
            }
        }

        return false;
    }
}
