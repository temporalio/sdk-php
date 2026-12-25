<?php

declare(strict_types=1);

namespace App\Lint\Helper;

use Psr\Log\LoggerInterface;
use Psr\Log\LoggerTrait;

final class Logger implements LoggerInterface
{
    use LoggerTrait;

    public function log($level, $message, array $context = []): void
    {
        file_put_contents('php://stderr', sprintf('[%s] %s', $level, $message));
    }
}
