<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Tests\Nexus\Fixtures\ServiceHandler;

use Temporal\Nexus\Attribute\Operation;
use Temporal\Nexus\Attribute\Service;

#[Service(name: 'ManualTokenService')]
interface ManualTokenService
{
    #[Operation]
    public function startExternal(string $input): string;

    #[Operation]
    public function startUncancellable(string $input): string;

    #[Operation]
    public function startAlreadyFinished(string $input): string;
}
