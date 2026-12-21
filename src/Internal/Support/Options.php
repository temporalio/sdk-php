<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Internal\Support;

use JetBrains\PhpStorm\Pure;

abstract class Options
{
    protected ?Diff $diff = null;

    /**
     * Options constructor.
     */
    public function __construct()
    {
        $this->diff = new Diff($this);
    }

    #[Pure]
    public static function new(): static
    {
        return new static();
    }

    public function __debugInfo(): array
    {
        $properties = \get_object_vars($this);
        unset($properties['diff']);

        $diff = $this->getDiff();
        $properties['#defaults'] = $diff->getDefaultProperties();
        $properties['#changed'] = $diff->getChangedProperties($this);

        return $properties;
    }

    #[Pure]
    protected function getDiff(): Diff
    {
        return $this->diff ?? new Diff(static::new());
    }
}
