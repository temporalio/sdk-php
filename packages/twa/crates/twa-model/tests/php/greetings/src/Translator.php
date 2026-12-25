<?php

declare(strict_types=1);

namespace Greetings;

use Temporal\Nexus\Attribute\Operation;
use Temporal\Nexus\Attribute\Service;

#[Service]
interface Translator
{
    #[Operation('to-latin')]
    public function translate(string $text): string;

    public function helper(): void;
}
