<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\FeatureParity\Source;

use Temporal\FeatureParity\Language\Language;

final readonly class Sdk
{
    public function __construct(
        public string $name,
        public string $dir,
        public Language $language,
        public array $roots,
        public array $exclude,
        public bool $usesEngine,
    ) {}

    public function withDir(string $dir): self
    {
        return new self($this->name, $dir, $this->language, $this->roots, $this->exclude, $this->usesEngine);
    }
}
