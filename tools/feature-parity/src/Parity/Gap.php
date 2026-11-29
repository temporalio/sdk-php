<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\FeatureParity\Parity;

use Temporal\FeatureParity\Spec\ItemKind;
use Temporal\FeatureParity\Spec\SpecItem;

final readonly class Gap
{
    public function __construct(
        public ItemKind $kind,
        public string $id,
        public array $usedBy,
        public bool $weak,
        public ?int $collapsedCount,
    ) {}

    public function concerns(SpecItem $item): bool
    {
        return $this->id === $item->id || ($this->collapsedCount !== null && $this->id === $item->group);
    }
}
