<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\FeatureParity\Spec;

abstract readonly class SpecItem
{
    public function __construct(
        public string $id,
        public ?string $group,
        public bool $workerOnly,
    ) {}

    abstract public function kind(): ItemKind;
}
