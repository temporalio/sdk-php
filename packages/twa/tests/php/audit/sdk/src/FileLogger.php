<?php

declare(strict_types=1);

namespace Example\Sdk;

use Psr\Log\LoggerInterface;
use Psr\Log\LoggerTrait;

final class FileLogger implements LoggerInterface
{
    use LoggerTrait;

    public function log($level, string|\Stringable $message, array $context = []): void
    {
        file_put_contents('php://stderr', $message);
    }
}
