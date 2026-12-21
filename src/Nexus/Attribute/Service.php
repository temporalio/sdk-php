<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Nexus\Attribute;

use Doctrine\Common\Annotations\Annotation\Target;
use Spiral\Attributes\NamedArgumentConstructor;

/**
 * Marks an interface as a Nexus service contract.
 *
 * Every method carrying {@see Operation} declares a separate Nexus operation. A class with
 * {@see ServiceHandler} serves the contract.
 *
 * By default, the service name is the short name of the interface; override it via {@see self::$name}
 * to decouple the wire contract from the PHP name.
 *
 * @Annotation
 * @NamedArgumentConstructor
 * @Target({ "CLASS" })
 */
#[\Attribute(\Attribute::TARGET_CLASS), NamedArgumentConstructor]
final class Service
{
    /**
     * @param string $name Service name as exposed over the wire. Empty means "use the contract's short name".
     */
    public function __construct(
        public readonly string $name = '',
    ) {}
}
