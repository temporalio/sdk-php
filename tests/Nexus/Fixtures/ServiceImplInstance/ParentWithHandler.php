<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Tests\Nexus\Fixtures\ServiceImplInstance;

use Temporal\Nexus\Attribute\ServiceHandler;
use Temporal\Tests\Nexus\Fixtures\Service\GenericServiceInterface;

#[ServiceHandler(GenericServiceInterface::class)]
class ParentWithHandler implements GenericServiceInterface
{
    public function operation(string $name): string
    {
        return 'parent';
    }
}
