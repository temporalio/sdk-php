<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Worker;

use Temporal\Internal\Marshaller\Meta\Marshal;

final class PollerBehaviorAutoscaling implements PollerBehavior
{
    #[Marshal(name: 'type')]
    private readonly string $type;

    /**
     * @param int<1, max> $minimum
     * @param int<1, max> $maximum
     * @param int<1, max> $initial
     */
    public function __construct(
        #[Marshal(name: 'minimum')]
        public readonly int $minimum = 1,
        #[Marshal(name: 'maximum')]
        public readonly int $maximum = 100,
        #[Marshal(name: 'initial')]
        public readonly int $initial = 5,
    ) {
        \assert($minimum >= 1);
        \assert($maximum >= $minimum);
        \assert($initial >= $minimum && $initial <= $maximum);

        $this->type = 'autoscaling';
    }
}
