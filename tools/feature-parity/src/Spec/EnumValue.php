<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\FeatureParity\Spec;

final readonly class EnumValue extends SpecItem
{
    public function __construct(
        string $group,
        public string $owner,
        public string $value,
        public array $shortForms,
        bool $workerOnly,
    ) {
        parent::__construct("$group.$value", $group, $workerOnly);
    }

    public function kind(): ItemKind
    {
        return ItemKind::Enum;
    }
}
