<?php

declare(strict_types=1);

namespace Temporal\Samples\Nexus\Service;

use Temporal\Nexus\Attribute\Operation;
use Temporal\Nexus\Attribute\Service;

#[Service]
interface SampleNexusService
{
    #[Operation]
    public function hello(HelloInput $input): HelloOutput;

    #[Operation]
    public function echo(EchoInput $input): EchoOutput;
}
