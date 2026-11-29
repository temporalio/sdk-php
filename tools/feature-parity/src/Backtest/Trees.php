<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\FeatureParity\Backtest;

use Temporal\FeatureParity\Git;
use Temporal\FeatureParity\Shell;
use Temporal\FeatureParity\Source\Sdk;

final readonly class Trees
{
    public function __construct(
        private string $workDir,
    ) {}

    public function prepare(Sdk $sdk, string $commit): TreePair
    {
        $without = "{$this->workDir}/$commit-without";
        $with = "{$this->workDir}/$commit-with";

        if (Git::isAncestor($sdk->dir, $commit)) {
            Git::archive($sdk->dir, 'HEAD', $sdk->roots, $without);
            Git::archive($sdk->dir, 'HEAD', $sdk->roots, $with);
            $patch = "{$this->workDir}/$commit.patch";
            \file_put_contents($patch, Git::diff($sdk->dir, "$commit^", $commit, $sdk->roots));
            try {
                Git::applyReverse($patch, $without);

                return new TreePair($without, $with, 'HEAD without the commit');
            } catch (\RuntimeException) {
                $this->remove($without);
                $this->remove($with);
            }
        }

        Git::archive($sdk->dir, "$commit^", $sdk->roots, $without);
        Git::archive($sdk->dir, $commit, $sdk->roots, $with);

        return new TreePair($without, $with, 'parent and commit');
    }

    public function removeAll(): void
    {
        $this->remove($this->workDir);
    }

    private function remove(string $dir): void
    {
        Shell::run('rm -rf ' . \escapeshellarg($dir));
    }
}
