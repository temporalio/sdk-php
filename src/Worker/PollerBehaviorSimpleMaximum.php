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

final class PollerBehaviorSimpleMaximum implements PollerBehavior
{
    #[Marshal(name: 'type')]
    private readonly string $type;

    /**
     * @param int<1, max> $maximum
     */
    public function __construct(
        #[Marshal(name: 'maximum')]
        public readonly int $maximum,
    ) {
        \assert($maximum >= 1);

        $this->type = 'simple_maximum';
    }
}
