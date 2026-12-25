<?php

declare(strict_types=1);

namespace App\Nexus;

use Temporal\Nexus\Attribute\Operation;
use Temporal\Nexus\Attribute\Service;

#[Service]
interface GreetingService
{
    #[Operation]
    public function greet(string $name): string;
}
