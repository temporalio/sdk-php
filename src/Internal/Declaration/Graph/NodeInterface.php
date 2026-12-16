<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Internal\Declaration\Graph;

/**
 * @template-implements \IteratorAggregate<mixed, NodeInterface>
 */
interface NodeInterface extends \Stringable, \IteratorAggregate, \Countable
{
    public function getReflection(): \ReflectionClass;
}
