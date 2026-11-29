<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\FeatureParity\Spec;

final readonly class Rpc extends SpecItem
{
    public function __construct(
        public string $service,
        public string $method,
        bool $workerOnly,
    ) {
        parent::__construct("$service.$method", null, $workerOnly);
    }

    public function kind(): ItemKind
    {
        return ItemKind::Rpc;
    }
}
