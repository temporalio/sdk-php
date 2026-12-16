<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Tests\Nexus\Fixtures\ServiceHandler;

use Temporal\Nexus\Attribute\ServiceHandler;

#[ServiceHandler(ManualTokenService::class)]
final class ManualTokenServiceHandler
{
    public readonly ExternalJobHandler $externalJobHandler;

    public function __construct()
    {
        $this->externalJobHandler = new ExternalJobHandler();
    }

    public function startExternal(): ExternalJobHandler
    {
        return $this->externalJobHandler;
    }

    public function startUncancellable(): UncancellableJobHandler
    {
        return new UncancellableJobHandler();
    }

    public function startAlreadyFinished(): FinishedJobHandler
    {
        return new FinishedJobHandler();
    }
}
