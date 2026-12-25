<?php

declare(strict_types=1);

namespace App\Nexus;

use Temporal\Nexus\Attribute\Operation;
use Temporal\Nexus\Attribute\Service;

#[Service(name: 'Welcome')]
interface WelcomeService
{
    #[Operation(name: 'welcome')]
    public function greet(string $name): Greeting;
}
